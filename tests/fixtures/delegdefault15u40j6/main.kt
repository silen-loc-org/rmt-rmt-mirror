@JvmInline
value class V(val x: Int)

class H(val a: Int, val b: Int = 3, val c: String = "c") {
    constructor(s: String) : this(s.length, 1)

    fun show() = "$a $b $c"
}

class HV(val a: V, val b: Int = 3, val c: String = "c") {
    constructor(s: String) : this(V(s.length), 1)

    fun show() = "${a.x} $b $c"
}

fun main() {
    println(H("abc").show())
    println(HV("abc").show())
}
