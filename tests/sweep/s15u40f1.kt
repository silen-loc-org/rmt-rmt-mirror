// A `val` initialized by a call, cast to a value class (`c as Sku`, `c as Sku?`, `c as? Sku`) and used as an argument,
// a return, a local or a template (row 15u40f1). The checked object is passed on as the box; a nullable cast over a
// reference keeps its `null`; a null `Any?` fails the `checkNotNull` of a non-null cast.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

fun call(): Any = Sku("a")

fun callNull(): Any? = null

fun callN(): Any? = Sku("b")

fun callQ(): Any = Qty(7)

fun takeSku(s: Sku) = println("takeSku ${s.code}")

fun takeAny(a: Any?) = println("takeAny $a")

fun argSkuAny() {
    val c = call()
    takeAny(c as Sku)
}

fun argNullableAny() {
    val c = call()
    takeAny(c as Sku?)
}

fun argNullableAnyNull() {
    val c = callNull()
    takeAny(c as Sku?)
}

fun argSafeAny() {
    val c = call()
    takeAny(c as? Sku)
}

fun argSafeAnyNull() {
    val c = callNull()
    takeAny(c as? Sku)
}

fun safeUnbox(): String? {
    val c = call()
    val s = c as? Sku
    return s?.code
}

fun safeUnboxNull(): String? {
    val c = callNull()
    val s = c as? Sku
    return s?.code
}

fun template() {
    val c = call()
    println("v=${c as Sku}")
}

fun retAny(): Any {
    val c = callN()
    return c as Sku
}

fun localAny(): Any {
    val c = call()
    val a: Any = c as Sku
    return a
}

fun localNullableAny(): Any? {
    val c = callN()
    val a: Any? = c as Sku?
    return a
}

fun qty(): Int {
    val c = callQ()
    return (c as Qty).units
}

fun main() {
    argSkuAny()
    argNullableAny()
    argNullableAnyNull()
    argSafeAny()
    argSafeAnyNull()
    println(safeUnbox())
    println(safeUnboxNull())
    template()
    println(retAny())
    println(localAny())
    println(localNullableAny())
    println(qty())
    val c = callNull()
    try {
        takeSku(c as Sku)
    } catch (e: NullPointerException) {
        println("npe")
    }
}
