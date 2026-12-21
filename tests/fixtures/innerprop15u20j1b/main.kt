class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }

    val held: In = In(2)
    private val secret: In = In(7)
    var mutable: In = In(8)
    val computed: In
        get() = In(9)
    val maybe: In? = In(3)

    fun reveal(): Int = secret.get() + mutable.k + computed.k
}

val top: Outer<String>.In = Outer("a").In(9)

fun main() {
    val o = Outer("x")
    println(o.held.get())
    println(o.held.k)
    println(o.reveal())
    o.mutable = o.In(10)
    println(o.mutable.get())
    println(o.computed.get())
    println(o.maybe?.get())
    println(top.get())
}
