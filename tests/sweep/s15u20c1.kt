// Sweep of row 15u20c1: an inner class of a generic class, built from main, from the outer's own code, with
// its result named as `Outer<U>.In` and `Outer<String>.In`.
class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }

    fun make(): In = In(5)

    fun mk() = In(6)

    fun local(): Int {
        val x = In(7)
        return x.k + x.get()
    }

    fun show(): String = "u=$u k=${make().k}"
}

fun build(o: Outer<String>): Outer<String>.In = o.In(3)

fun main() {
    val o = Outer("x")
    val i = o.In(1)
    println(i.get())
    println(o.make().k)
    println(o.mk().get())
    println(o.local())
    println(build(o).k)
    println(o.show())
    val n = Outer(4)
    println(n.make().get())
}
