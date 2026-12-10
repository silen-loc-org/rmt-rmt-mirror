// A value class of the module where another type is expected: a local, an argument, a return, an `as` cast and an `if`
// value of a reference type are boxed by the value class's `box-impl`. A cast back from `Any` is checked and unboxed
// (`checkcast; unbox-impl`). Nullable values over a reference are the underlying value, boxed by a null check.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Id(val v: Long)

@JvmInline
value class Version(val raw: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int = raw.compareTo(other.raw)
}

fun takeAny(a: Any) = println(a)

fun takeAnyNullable(a: Any?) = println(a)

fun localAny(q: Qty): Any {
    val a: Any = q
    return a
}

fun localAnyNullable(q: Qty): Any? {
    val a: Any? = q
    return a
}

fun localSkuAny(s: Sku): Any {
    val a: Any = s
    return a
}

fun localCmp(v: Version): Comparable<Version> {
    val c: Comparable<Version> = v
    return c
}

fun argAny(q: Qty) = takeAny(q)

fun argAnyNullable(s: Sku) = takeAnyNullable(s)

fun argSkuAny(s: Sku) = takeAny(s)

fun retAny(q: Qty): Any = q

fun retAnyBlock(q: Id): Any {
    return q
}

fun retSkuAny(s: Sku): Any = s

fun retAnyNullableSku(s: Sku?): Any? = s

fun castAny(q: Qty): Any = q as Any

fun castAnyNullable(s: Sku): Any? = s as Any?

fun castBack(a: Any): Sku = a as Sku

fun castBackNullable(a: Any?): Sku? = a as Sku?

fun castBackQty(a: Any): Qty = a as Qty

fun castBackId(a: Any): Id = a as Id

fun ifAny(c: Boolean, s: Sku): Any = if (c) s else "s"

fun ifAnyId(c: Boolean, i: Id): Any = if (c) i else "i"

fun cmpArg(v: Version): Comparable<Version> = v

fun main() {
    println(localAny(Qty(1)))
    println(localAnyNullable(Qty(2)))
    println(localSkuAny(Sku("s")))
    println(localCmp(Version(3)))
    argAny(Qty(4))
    argAnyNullable(Sku("n"))
    argSkuAny(Sku("a"))
    println(retAny(Qty(6)))
    println(retAnyBlock(Id(7L)))
    println(retSkuAny(Sku("r")))
    println(retAnyNullableSku(Sku("q")))
    println(retAnyNullableSku(null))
    println(castAny(Qty(9)))
    println(castAnyNullable(Sku("c")))
    println(castBack(Sku("x")))
    println(castBackNullable(Sku("y")))
    println(castBackNullable(null))
    println(castBackQty(Qty(11)))
    println(castBackId(Id(12L)))
    println(ifAny(true, Sku("i")))
    println(ifAny(false, Sku("j")))
    println(ifAnyId(true, Id(13L)))
    println(cmpArg(Version(14)))
}
