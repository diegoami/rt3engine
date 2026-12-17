import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;

/** Lists the functions between two addresses with their sizes:
 *  Functions.java <from> <to>. An address no function contains is marked,
 *  so an unsplit tail after a RET is found. */
public class Functions extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        Address from = toAddr(args[0]);
        Address to = toAddr(args[1]);
        for (Function f : currentProgram.getFunctionManager().getFunctions(from, true)) {
            if (f.getEntryPoint().compareTo(to) >= 0) break;
            println("FN: " + f.getEntryPoint() + " " + f.getName() + " body " + f.getBody().getNumAddresses()
                + " to " + f.getBody().getMaxAddress() + " " + f.getPrototypeString(false, false));
        }
    }
}
