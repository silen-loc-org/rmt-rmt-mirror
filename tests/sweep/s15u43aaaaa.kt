class Profile(val name: String?, val tag: String?)

class Req(val code: Int, val label: String)

fun build(code: Int, label: String): Req = Req(code, label)

fun retTrim(p: Profile): String {
    val later = 4
    println(later)
    return p.name?.let { it.trim() } ?: "none"
}

fun argTrim(p: Profile): Req {
    val later = 6
    println(later)
    return build(2, p.name?.let { it.trim() } ?: "none")
}

fun exprTrim(s: String?): String = s?.let { it.trim() } ?: "n"

fun localTrim(s: String?): String {
    val later = 2
    println(later)
    val x = s?.let { it.trim() } ?: "n"
    return x
}

fun main() {
    val p = Profile(" ann ", null)
    val q = Profile(null, "t")
    println(retTrim(p))
    println(retTrim(q))
    println(argTrim(p).label)
    println(argTrim(q).label)
    println(exprTrim(" a "))
    println(exprTrim(null))
    println(localTrim(" b "))
    println(localTrim(null))
}
