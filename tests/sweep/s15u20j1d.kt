// Sweep of row 15u20j1d: a constructor parameter of an inner class of a generic class's type (`Outer<String>.In`):
// a primary constructor with `val` and plain parameters, a secondary constructor, a generic class whose parameter
// names `Outer<T>.In` with its own type parameter, and a nullable parameter.
class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }
}

class Holder(val h: Outer<String>.In)

class Plain(p: Outer<String>.In) {
    val q: Int = p.k * 2
}

class Second(val a: Int) {
    var b: Int = 0

    constructor(o: Outer<String>.In, extra: Int) : this(extra) {
        b = o.k + extra
    }
}

class Generic<T>(val o: Outer<T>.In, val tag: T) {
    fun show(): String = "$tag:${o.k}"
}

class Nullable(val n: Outer<String>.In?) {
    fun size(): Int = n?.k ?: -1
}

enum class E(val x: Outer<String>.In) {
    A(Outer("e").In(1)),
    B(Outer("f").In(2));

    fun value(): Int = x.k
}

fun main() {
    println(E.A.value())
    println(E.B.x.get())
    val h = Holder(Outer("a").In(3))
    println(h.h.get())
    println(h.h.k)
    println(Plain(Outer("b").In(4)).q)
    println(Second(Outer("c").In(5), 6).b)
    println(Second(Outer("c").In(5), 6).a)
    println(Generic(Outer(1).In(7), 8).show())
    println(Nullable(Outer("d").In(9)).size())
    println(Nullable(null).size())
}
