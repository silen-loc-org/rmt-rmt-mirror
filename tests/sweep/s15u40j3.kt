// A value class whose primary constructor parameter has a default, left out at a call (row 15u40j3).
@JvmInline
value class W(val x: Int = 5)

@JvmInline
value class Name(val s: String = "anon")

@JvmInline
value class Ratio(val r: Double = 0.5)

@JvmInline
value class Flag(val on: Boolean = true)

@JvmInline
value class Code(val c: Long = 7L)

class Holder(val w: W = W(), val n: Name = Name()) {
    fun total(): Int = w.x + W().x
    companion object {
        fun make(): Holder = Holder(W(), Name("c"))
        val fallback = Name()
    }
}

fun use(w: W): Int = w.x * 2

fun main() {
    val w = W()
    val v = W(7)
    println(w.x + v.x)
    println(Name().s + Name("x").s)
    println(Ratio().r + Ratio(1.5).r)
    println(Flag().on)
    println(Code().c + Code(3L).c)
    println(use(W()))
    val h = Holder()
    println(h.total())
    println(h.n.s + Holder.make().n.s)
    println(Holder.fallback.s)
}
