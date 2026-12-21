sealed class Instr {
    data class Push(val v: Int) : Instr()
    data class Load(val slot: Int) : Instr()
    data class Store(val slot: Int) : Instr()
    data class Jz(val target: Int) : Instr()
    data class Jmp(val target: Int) : Instr()
    object Add : Instr()
    object Mul : Instr()
    object Sub : Instr()
    object Print : Instr()
    object Halt : Instr()
}

class VmError(msg: String) : RuntimeException(msg)

class Vm(private val code: List<Instr>, slots: Int = 4) {
    private val stack = IntArray(32)
    private var sp = 0
    private val locals = IntArray(slots)
    private var pc = 0
    val output = StringBuilder()
    var steps = 0
        private set

    private fun push(v: Int) {
        if (sp == stack.size) throw VmError("stack overflow at pc=$pc")
        stack[sp++] = v
    }

    private fun pop(): Int {
        if (sp == 0) throw VmError("stack underflow at pc=$pc")
        return stack[--sp]
    }

    fun run(limit: Int = 1000): Int {
        while (true) {
            if (steps++ >= limit) throw VmError("step limit")
            val ins = code.getOrNull(pc) ?: throw VmError("pc out of range: $pc")
            pc++
            when (ins) {
                is Instr.Push -> push(ins.v)
                is Instr.Load -> push(locals[ins.slot])
                is Instr.Store -> locals[ins.slot] = pop()
                is Instr.Jz -> if (pop() == 0) pc = ins.target
                is Instr.Jmp -> pc = ins.target
                Instr.Add -> push(pop() + pop())
                Instr.Mul -> push(pop() * pop())
                Instr.Sub -> {
                    val b = pop()
                    val a = pop()
                    push(a - b)
                }
                Instr.Print -> output.append(pop()).append(' ')
                Instr.Halt -> return if (sp > 0) stack[sp - 1] else -1
            }
        }
    }
}

// computes factorial of n (slot 0) into slot 1, printing each partial product
fun factorialProgram(n: Int): List<Instr> = listOf(
    Instr.Push(n), Instr.Store(0),
    Instr.Push(1), Instr.Store(1),
    // loop at 4
    Instr.Load(0), Instr.Jz(15),
    Instr.Load(1), Instr.Load(0), Instr.Mul, Instr.Store(1),
    Instr.Load(1), Instr.Print,
    Instr.Load(0), Instr.Push(1), Instr.Sub, Instr.Store(0),
    // 15 ... (wrong target trick avoided below)
    Instr.Jmp(4),
    Instr.Load(1), Instr.Halt,
)

fun main() {
    val prog = factorialProgram(5)
    val vm = Vm(prog)
    println("result=${vm.run()} steps=${vm.steps}")
    println("out: ${vm.output.toString().trim()}")

    val tooDeep = listOf(Instr.Push(1), Instr.Jmp(0))
    try {
        Vm(tooDeep).run(limit = 50)
    } catch (e: VmError) {
        println("error: ${e.message}")
    }

    val underflow = Vm(listOf(Instr.Push(2), Instr.Add, Instr.Halt))
    try {
        underflow.run()
    } catch (e: VmError) {
        println("error: ${e.message}")
    }

    val arith = listOf(
        Instr.Push(7), Instr.Push(3), Instr.Sub,
        Instr.Push(4), Instr.Mul, Instr.Print,
        Instr.Push(9), Instr.Push(2), Instr.Add, Instr.Halt,
    )
    val a = Vm(arith)
    println("arith=${a.run()} out=${a.output.trim()}")

    val counting = listOf(
        Instr.Push(3), Instr.Store(2),
        Instr.Load(2), Instr.Jz(9),
        Instr.Load(2), Instr.Print,
        Instr.Load(2), Instr.Push(1), Instr.Sub,
        Instr.Store(2), Instr.Jmp(2),
    )
    val c = Vm(counting)
    try {
        c.run(limit = 200)
    } catch (e: VmError) {
        println("counting ended: ${e.message}")
    }
    println("counted: ${c.output}")
    println(Instr.Push(3) == Instr.Push(3))
    println(listOf(Instr.Add, Instr.Halt).map { it.toString() })
}
