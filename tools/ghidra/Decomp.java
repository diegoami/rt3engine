import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;

public class Decomp extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        println("PROGRAM " + currentProgram.getName() + " base " + currentProgram.getImageBase());
        DecompInterface di = new DecompInterface();
        di.openProgram(currentProgram);
        for (String a : args) {
            Address addr = toAddr(a);
            Function f = getFunctionContaining(addr);
            if (f == null) { println("NOFUNC " + a); continue; }
            DecompileResults r = di.decompileFunction(f, 120, monitor);
            println("=== " + f.getName() + " @ " + f.getEntryPoint() + " ===");
            println(r.getDecompiledFunction() == null ? "FAILED " + r.getErrorMessage() : r.getDecompiledFunction().getC());
        }
    }
}
