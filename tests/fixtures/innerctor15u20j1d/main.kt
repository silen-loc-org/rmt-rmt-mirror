class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }
}

class Holder(val h: Outer<String>.In)

class Plain(p: Outer<String>.In) {
    val q: Int = p.k
}

fun main() {
    val h = Holder(Outer("a").In(3))
    println(h.h.get())
    println(h.h.k)
    println(Plain(Outer("b").In(4)).q)
}
