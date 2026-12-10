// A statement `when` whose branches have different types (Boolean, StringBuilder, Unit) and one `break`.
sealed class Op {
    object Add : Op()
    object Show : Op()
    object Stop : Op()
}

fun run(ops: List<Op>, out: StringBuilder, log: MutableList<Int>) {
    for (i in 0..10) {
        when (ops[i % ops.size]) {
            is Op.Add -> log.add(i)
            is Op.Show -> out.append('s')
            else -> break
        }
    }
}

fun main() {
    val out = StringBuilder()
    val log = mutableListOf<Int>()
    run(listOf(Op.Add, Op.Show, Op.Stop), out, log)
    println("$out $log")
}
