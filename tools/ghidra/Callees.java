import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;

/** Lists the functions that the function at an address calls, with how often
 *  and where: Callees.java <addr>. Only calls are followed: a jump to
 *  another function's entry is left out, so a tail call must be read from
 *  the listing. */
public class Callees extends GhidraScript {
    @Override
    public void run() throws Exception {
        Address target = toAddr(getScriptArgs()[0]);
        Function f = getFunctionContaining(target);
        if (f == null) { println("NOFUNC " + target); return; }
        println("FN " + f.getEntryPoint() + " " + f.getBody().getMaxAddress() + " " + f.getName());
        ReferenceManager rm = currentProgram.getReferenceManager();
        for (Instruction ins = getInstructionAt(f.getEntryPoint()); ins != null && f.getBody().contains(ins.getAddress());
             ins = ins.getNext()) {
            for (Reference r : rm.getReferencesFrom(ins.getAddress())) {
                if (!r.getReferenceType().isCall()) continue;
                Address to = r.getToAddress();
                Function g = getFunctionAt(to);
                println("  " + ins.getAddress() + " -> " + to + " " + (g == null ? "(no function)" : g.getName())
                    + (r.getReferenceType().isComputed() ? " computed" : ""));
            }
        }
    }
}
