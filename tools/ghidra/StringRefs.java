import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.mem.*;
import ghidra.program.model.symbol.*;

/** Finds each given string in the program and lists the instructions that
 *  reference it, each with its enclosing function:
 *  StringRefs.java "<string>" ["<string>" ...].
 *  A string Ghidra has not defined is looked for in the program's bytes. */
public class StringRefs extends GhidraScript {
    @Override
    public void run() throws Exception {
        for (String want : getScriptArgs()) {
            Address found = locate(want);
            println("SR: STRING \"" + want + "\" at " + (found == null ? "(not found)" : found.toString()));
            if (found == null) continue;
            int n = 0;
            for (Reference r : getReferencesTo(found)) {
                Function f = getFunctionContaining(r.getFromAddress());
                Instruction ins = getInstructionAt(r.getFromAddress());
                println("SR: REF " + r.getFromAddress() + " " + r.getReferenceType() + " in "
                    + (f == null ? "(none)" : f.getName() + "@" + f.getEntryPoint()) + "  " + ins);
                n++;
            }
            if (n == 0) println("SR: REF (none)");
        }
    }

    private Address locate(String want) throws Exception {
        for (Data d : currentProgram.getListing().getDefinedData(true)) {
            if (d.hasStringValue() && want.equals(d.getValue())) return d.getAddress();
        }
        byte[] needle = want.getBytes("ISO-8859-1");
        Memory mem = currentProgram.getMemory();
        for (MemoryBlock block : mem.getBlocks()) {
            if (!block.isInitialized() || block.getSize() > (1L << 28)) continue;
            byte[] bytes = new byte[(int) block.getSize()];
            mem.getBytes(block.getStart(), bytes);
            for (int i = 0; i + needle.length + 1 <= bytes.length; i++) {
                int j = 0;
                while (j < needle.length && bytes[i + j] == needle[j]) j++;
                // The whole string, and no more: the byte after it is a terminator.
                if (j == needle.length && bytes[i + j] == 0) {
                    return block.getStart().add(i);
                }
            }
        }
        return null;
    }
}
