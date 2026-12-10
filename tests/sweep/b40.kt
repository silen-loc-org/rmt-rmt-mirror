// A small stack machine: sealed instructions, a Deque-backed VM, an exhaustive when, and a program listing.
sealed class Instr {
    data class Push(val v: Long) : Instr()
    data class Load(val slot: Int) : Instr()
    data class Store(val slot: Int) : Instr()
    data class BinOp(val op: Char) : Instr()
    data class JumpIfZero(val target: Int) : Instr()
    object Print : Instr()
    object Halt : Instr()
}

class Vm(private val program: List<Instr>) {
    private val stack = ArrayDeque<Long>()
    private val slots = LongArray(4)
    private val out = StringBuilder()
    var steps = 0
        private set

    private fun pop(): Long = stack.removeLastOrNull() ?: error("stack underflow")

    fun run(maxSteps: Int = 500): String {
        var pc = 0
        while (pc in program.indices) {
            if (++steps > maxSteps) {
                out.append("[limit]")
                break
            }
            when (val ins = program[pc]) {
                is Instr.Push -> stack.addLast(ins.v)
                is Instr.Load -> stack.addLast(slots[ins.slot])
                is Instr.Store -> slots[ins.slot] = pop()
                is Instr.BinOp -> {
                    val b = pop()
                    val a = pop()
                    stack.addLast(
                        when (ins.op) {
                            '+' -> a + b
                            '-' -> a - b
                            '*' -> a * b
                            '%' -> a % b
                            '<' -> if (a < b) 1L else 0L
                            else -> error("bad op ${ins.op}")
                        }
                    )
                }
                is Instr.JumpIfZero -> if (pop() == 0L) {
                    pc = ins.target
                    continue
                }
                Instr.Print -> out.append(stack.lastOrNull()).append(' ')
                Instr.Halt -> break
            }
            pc++
        }
        return out.toString().trim()
    }
}

fun listing(program: List<Instr>): List<String> =
    program.mapIndexed { i, ins -> "%02d %s".format(i, ins.toString()) }

fun main() {
    // sum = 0; i = 5; while (i) { sum = sum + i; i = i - 1 }; print sum
    val sumProgram = listOf(
        Instr.Push(0), Instr.Store(0),
        Instr.Push(5), Instr.Store(1),
        Instr.Load(1), Instr.JumpIfZero(16),
        Instr.Load(0), Instr.Load(1), Instr.BinOp('+'), Instr.Store(0),
        Instr.Load(1), Instr.Push(1), Instr.BinOp('-'), Instr.Store(1),
        Instr.Push(0), Instr.JumpIfZero(4),
        Instr.Load(0), Instr.Print, Instr.Halt
    )
    val vm = Vm(sumProgram)
    println(vm.run())
    println("steps=${vm.steps}")

    println(Vm(listOf(Instr.Push(7), Instr.Push(3), Instr.BinOp('%'), Instr.Print)).run())
    println(Vm(listOf(Instr.Push(2), Instr.Push(9), Instr.BinOp('<'), Instr.Print)).run())
    println(Vm(listOf(Instr.Push(1), Instr.BinOp('+'))).run().isEmpty())
    println(Vm(listOf(Instr.Push(0), Instr.JumpIfZero(0))).run(maxSteps = 10))

    for (line in listing(listOf(Instr.Push(4), Instr.Store(2), Instr.Halt)).take(3)) println(line)
    println(Instr.Push(3) == Instr.Push(3))
    println(Instr.Print is Instr)
    println(sumProgram.count { it is Instr.Load })
    println(sumProgram.filterIsInstance<Instr.BinOp>().map { it.op })
}
