class E private constructor(val a: Int, val b: Int = 0) {
    companion object {
        fun make() = E(1)
        fun full() = E(1, 2)
    }
    fun show() = "$a $b"
}

class F private constructor(val a: Int, val b: Long = 7L, val c: String = "x") {
    constructor(s: String) : this(s.length)

    companion object {
        fun make() = F(2)
    }

    fun show() = "$a $b $c"
}

fun main() {
    println(E.make().show())
    println(E.full().show())
    println(F.make().show())
    println(F("abcd").show())
}
