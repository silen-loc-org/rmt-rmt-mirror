// An override of a generic member that takes or returns a value class: the override is mangled, and the
// bridge under the erased name unboxes its parameters (`checkcast; unbox-impl`) and boxes its result (`box-impl`).
interface Handler<T> {
    fun handle(t: T): String
    fun get(): T
}

@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val n: Int)

@JvmInline
value class Cents(val v: Long)

class SkuHandler : Handler<Sku> {
    override fun handle(t: Sku): String = "sku:" + t.code
    override fun get(): Sku = Sku("default")
}

class QtyHandler : Handler<Qty> {
    override fun handle(t: Qty): String = "qty:" + t.n
    override fun get(): Qty = Qty(3)
}

class CentsHandler : Handler<Cents> {
    override fun handle(t: Cents): String = "cents:" + t.v
    override fun get(): Cents = Cents(5L)
}

abstract class Base<T> {
    abstract fun pick(t: T, u: T): T
}

class SkuBase : Base<Sku>() {
    override fun pick(t: Sku, u: Sku): Sku = if (t.code.length > u.code.length) t else u
}

interface Getter<T> {
    fun value(): T
}

class SkuGetter(s: String) : Getter<Sku> {
    private val sku = Sku(s)
    override fun value(): Sku = sku
}

fun useHandler(h: Handler<Sku>, s: Sku): String = h.handle(s)

fun main() {
    val h: Handler<Sku> = object : Handler<Sku> {
        override fun handle(t: Sku): String = "anon:" + t.code
        override fun get(): Sku = Sku("anon")
    }
    println(h.handle(Sku("x")))
    println(h.get())
    println(useHandler(h, Sku("y")))
    val s: Handler<Sku> = SkuHandler()
    println(s.handle(Sku("z")))
    println(s.get())
    val q: Handler<Qty> = QtyHandler()
    println(q.handle(Qty(7)))
    println(q.get())
    val c: Handler<Cents> = CentsHandler()
    println(c.handle(Cents(9L)))
    println(c.get())
    val b: Base<Sku> = SkuBase()
    println(b.pick(Sku("ab"), Sku("abc")))
    val g: Getter<Sku> = SkuGetter("got")
    println(g.value())
}
