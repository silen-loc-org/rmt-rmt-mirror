// A `val` initialized by a call is checked again when it is cast (`c as Sku` of an `Any`): kotlinc reads it again after
// `checkNotNull` (`aload; ldc; checkNotNull; aload; checkcast; unbox-impl`). A nullable target (`as Sku?`) and `as?`
// need no `checkNotNull`. The checked object is the argument or the result of an `Any` consumer, with no unbox.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

fun call(): Any = Sku("a")

fun callN(): Any? = Sku("b")

fun callQ(): Any = Qty(7)

fun takeSku(s: Sku) = println(s)

fun takeAny(a: Any?) = println(a)

fun localCast(): Sku {
    val c = call()
    val s = c as Sku
    return s
}

fun localCastNullable(): Sku? {
    val c = call()
    val s = c as Sku?
    return s
}

fun localCastSafe(): Sku? {
    val c = call()
    val s = c as? Sku
    return s
}

fun localCastFromNullable(): Sku {
    val c = callN()
    val s = c as Sku
    return s
}

fun localCastNullableFromNullable(): Sku? {
    val c = callN()
    return c as Sku?
}

fun argCastLocal() {
    val c = call()
    takeSku(c as Sku)
}

fun argAny() {
    val c = call()
    takeAny(c as Sku)
}

fun argSafeAny() {
    val c = call()
    takeAny(c as? Sku)
}

fun template() {
    val c = call()
    println("v=${c as Sku}")
}

fun retCast(): Sku {
    val c = call()
    return c as Sku
}

fun retAny(): Any {
    val c = call()
    return c as Sku
}

fun retSkuFromAny(): Sku {
    val c = call()
    val s: Sku = c as Sku
    return s
}

fun localAny(): Any {
    val c = call()
    val a: Any = c as Sku
    return a
}

fun qtyCast(): Int {
    val c = callQ()
    return (c as Qty).units
}

fun qtyCastVal(): Qty {
    val c = callQ()
    return c as Qty
}

fun printCast() {
    val c = call()
    println(c as Sku)
}

fun plainVal() {
    val c = call()
    println(c)
}

fun main() {
    println(localCast())
    println(localCastNullable())
    println(localCastSafe())
    println(localCastFromNullable())
    println(localCastNullableFromNullable())
    argCastLocal()
    argAny()
    argSafeAny()
    template()
    println(retCast())
    println(retAny())
    println(retSkuFromAny())
    println(localAny())
    println(qtyCast())
    println(qtyCastVal())
    printCast()
    plainVal()
}
