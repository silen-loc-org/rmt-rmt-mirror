// A value class parameter's marker constructor with a companion's static initializer and accessors (row 15u40j5).
@JvmInline
value class V(val x: Int)

class F(val a: V, val b: Int = 0) {
    companion object {
        val k = "k"
        private var count = 0
        fun make(): F {
            count++
            return F(V(1))
        }
        fun two() = F(V(2), 5)
        fun total() = count
    }
    fun show() = "${a.x} $b"
}

class E(val a: V, val b: Int) {
    companion object {
        val s: String = "s"
        private val secret = 9
        fun make() = E(V(3), secret)
    }
    fun show() = "${a.x} $b"
}

class G(val a: V) {
    private var n = 4
    companion object {
        fun build(v: Int) = G(V(v))
    }
    fun bump() = ++n
}

fun main() {
    println(F.make().show())
    println(F.two().show())
    println(F.total())
    println(E.make().show())
    println(F.k + E.s)
    println(G.build(6).bump())
}
