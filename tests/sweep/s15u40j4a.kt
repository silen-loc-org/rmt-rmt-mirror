@JvmInline
value class V(val x: Int)

class G<T>(val t: T) {
    constructor(v: V) : this(v.x as T)
}

class H(val name: String) {
    constructor(v: V, tag: String = "t") : this("$tag${v.x}")

    fun show() = name
}

fun main() {
    println(H(V(6)).show())
    println(G<Int>(V(3)).t)
}
