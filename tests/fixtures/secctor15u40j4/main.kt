class S(val s: String)

@JvmInline
value class V(val x: Int)

class G<T>(val s: S, val t: T, val b: Int = 0) {
    constructor(v: V, b: Int = 1) : this(S("v"), v.x as T, b)

    fun show() = "${s.s} $t $b"
}

fun main() {
    println(G<Int>(V(3)).show())
    println(G<Int>(V(4), 2).show())
}
