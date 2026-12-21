// Secondary constructors with a value class parameter, a private one and one with a default String (row 15u40j4).
@JvmInline
value class V(val x: Int)

class H(val name: String) {
    constructor(v: V) : this("h${v.x}")
    constructor(v: V, tag: String = "t") : this("$tag${v.x}")

    fun show() = name
}

class Y(val s: String) {
    private constructor(i: Long, t: String) : this(t)
    constructor(i: Int) : this("x$i")
    constructor(v: V, t: String) : this(t + v.x)

    fun show() = s
}

fun main() {
    println(H(V(6)).show())
    println(H(V(7), "x").show())
    println(H(V(8)).show())
    println(Y(1).show())
    println(Y(V(2), "y").show())
}
