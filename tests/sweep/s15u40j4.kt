// A secondary constructor with a value class parameter: private, with the public marker constructor and
// the `$default` (row 15u40j4). The string template of `H` is in s15u40j4b.kt (row 15u40j4a).
class S(val s: String)

@JvmInline
value class V(val x: Int)

class G<T>(val s: S, val t: T, val b: Int = 0) {
    constructor(v: V, b: Int = 1) : this(S("v"), v.x as T, b)

    // A same-class call of the secondary constructor, with and without the default.
    fun twin(): G<T> = G(V(9), 3)

    fun show() = "${s.s} $t $b"
}

fun main() {
    println(G<Int>(V(3)).show())
    println(G<Int>(V(4), 2).show())
    println(G<Int>(V(5)).twin().show())
}
