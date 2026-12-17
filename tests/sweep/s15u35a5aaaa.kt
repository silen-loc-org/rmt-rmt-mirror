// Boxed initializers of local values with a declared supertype: the box is cast to it (row 15u35a5aaaa).
fun locals(flag: Boolean): String {
    val n: Number = 6
    val c: Comparable<Int> = 7
    val s: java.io.Serializable = 8
    val a: Any? = 5
    val i: Int? = 9
    val d: Number = 3.5
    val ch: Comparable<Char> = 'x'
    val cs: CharSequence = "abc"
    val nn: Number? = if (flag) 10 else null
    return "${n.toDouble() + 1.0} ${c.compareTo(3)} $s $a $i $d $ch ${cs.length} $nn"
}

fun shadowed() {
    var c: Comparable<Int> = 7
    println(c)
    var n: Number = 6
    println(n.toLong() * 2)
}

fun main() {
    println(locals(true))
    println(locals(false))
    shadowed()
}
