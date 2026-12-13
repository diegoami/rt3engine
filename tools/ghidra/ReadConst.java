import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;

/** Prints the float and double at each address: ReadConst.java <addr>... */
public class ReadConst extends GhidraScript {
    @Override
    public void run() throws Exception {
        for (String a : getScriptArgs()) {
            Address at = toAddr(a);
            float f = Float.intBitsToFloat(currentProgram.getMemory().getInt(at));
            double d = Double.longBitsToDouble(currentProgram.getMemory().getLong(at));
            println(a + " float=" + f + " double=" + d + " int=" + currentProgram.getMemory().getInt(at));
        }
    }
}
