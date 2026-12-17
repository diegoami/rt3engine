import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.mem.*;

/** Prints, for each address, the C string there, and then the 8 doublewords
 *  that follow it (more with a following "+<n>"), as a string when one
 *  points at it: ReadStr.java <addr> [+<n>] ... (a table of pointers to
 *  strings reads at a glance). */
public class ReadStr extends GhidraScript {
    @Override
    public void run() throws Exception {
        Memory mem = currentProgram.getMemory();
        String[] args = getScriptArgs();
        for (int a = 0; a < args.length; a++) {
            Address at = toAddr(args[a]);
            int count = 8;
            if (a + 1 < args.length && args[a + 1].startsWith("+")) {
                count = Integer.parseInt(args[++a].substring(1));
            }
            println("STR: " + args[a] + " \"" + cstring(mem, at) + "\"");
            for (int i = 0; i < count; i++) {
                Address slot = at.add(4L * i);
                long pointer = Integer.toUnsignedLong(mem.getInt(slot));
                String text = "";
                if (pointer >= 0x400000L && pointer < 0x600000L) {
                    text = "\"" + cstring(mem, toAddr(pointer)) + "\"";
                }
                println("STR:   +" + (4 * i) + " [" + slot + "] 0x" + Long.toHexString(pointer) + " " + text);
            }
        }
    }

    private static String cstring(Memory mem, Address at) {
        StringBuilder out = new StringBuilder();
        try {
            for (int i = 0; i < 200; i++) {
                byte b = mem.getByte(at.add(i));
                if (b == 0) break;
                out.append(b >= 0x20 && b < 0x7f ? (char) b : '.');
            }
        } catch (Exception e) {
            out.append(" <unreadable>");
        }
        return out.toString();
    }
}
