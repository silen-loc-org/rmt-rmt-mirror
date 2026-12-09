// A safe call on the local it assigns: `t = t?.plus("y")` (a `var` receiver is copied to a temporary), `t = t?.uppercase()`,
// `t = t?.trim()`, and a safe call on a parameter or a `val` (read in place). Rows 15u36ah.
fun k(): String? = "a"

fun plusVar(p: String?): String? {
    var t = p
    t = t?.plus("y")
    return t
}

fun plusArg(p: String?, n: String): String? {
    var t = p
    t = t?.plus(n)
    return t
}

fun upper(p: String?): String? {
    var s = p
    s = s?.uppercase()
    return s
}

fun trimmed(p: String?): String? {
    var t = p
    t = t?.trim()
    return t
}

fun paramPlus(p: String?): String? {
    val r = p?.plus("y")
    return r
}

fun valPlus(p: String?): String? {
    val a = p
    val r = a?.plus("y")
    return r
}

fun varPlus(p: String?): String? {
    var t = p
    val r = t?.plus("y")
    return r
}

fun callPlus(): String? {
    val r = k()?.plus("y")
    return r
}

fun chainPlus(p: String?): String? {
    val r = p?.plus("a")?.plus("b")
    return r
}

fun chainTrim(p: String?): String? = p?.trim()?.plus("a")

fun main() {
    println(plusVar("x"))
    println(plusVar(null))
    println(plusArg("x", "z"))
    println(upper("ab"))
    println(upper(null))
    println(trimmed(" a "))
    println(paramPlus("p"))
    println(paramPlus(null))
    println(valPlus("v"))
    println(varPlus("w"))
    println(varPlus(null))
    println(callPlus())
    println(chainPlus("c"))
    println(chainTrim(" t "))
}
