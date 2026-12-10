// An override of a generic member that takes a nullable value class: the mangled override takes the underlying `String`
// (`Sku?`), and its bridge under the erased name casts the argument to `Sku`, unboxes it with a null check
// (`checkcast; dup; ifnull; unbox-impl; goto; pop; aconst_null`), and calls the override. A `Qty?` argument is its box,
// cast only (derived from kotlinc output, probe `c2`).
interface Handler<T> {
    fun handle(t: T): String
}

@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

class SkuHandler : Handler<Sku?> {
    override fun handle(t: Sku?): String {
        return if (t == null) "none" else "some"
    }
}

class QtyHandler : Handler<Qty?> {
    override fun handle(t: Qty?): String {
        return if (t == null) "none" else "q"
    }
}

fun main() {
    val h: Handler<Sku?> = SkuHandler()
    println(h.handle(Sku("a")))
    println(h.handle(null))
    val q: Handler<Qty?> = QtyHandler()
    println(q.handle(Qty(3)))
    println(q.handle(null))
}
