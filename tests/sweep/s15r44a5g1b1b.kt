enum class E(@JvmField val code: Int) {
    A(1), B(2);

    @JvmField var tag = 0
    @JvmField val twice = code * 2
    @JvmField var big: Long = 7L

    fun inc(): Int {
        tag++
        tag += 2
        big++
        return tag + code + twice + big.toInt()
    }
}

enum class S(@JvmField val label: String, @JvmField val n: Int) {
    X("x", 10), Y("y", 20);

    fun show() = "$label$n"
}

fun main() {
    println(E.A.code)
    E.B.tag = 3
    println(E.B.tag)
    println(E.A.inc())
    val e = E.B
    e.tag++
    e.tag--
    println(e.tag + e.code)
    println(E.values().size)
    println(S.X.label + S.Y.n)
    println(S.X.show())
    println(E.B.twice)
}
