class Profile(val name: String?, val tag: String?)

class Req(val code: Int, val label: String)

fun build(code: Int, label: String): Req = Req(code, label)

fun argShape(p: Profile): Req {
    val later = 3
    println(later)
    return build(1, p.name?.let { it + "x" } ?: "none")
}

fun retShape(p: Profile): Int {
    val later = 4
    println(later)
    return p.name?.let { it.length * 10 } ?: 0
}

fun rereadShape(p: Profile): Req {
    val later = 5
    println(later)
    return build(2, p.tag?.let { p.tag + "!" } ?: "dflt")
}

fun rereadRet(p: Profile): String {
    val later = 6
    println(later)
    return p.tag?.let { p.tag + "?" } ?: "x"
}

fun main() {
    val p = Profile("ann", null)
    val q = Profile(null, "tg")
    println(argShape(p).label)
    println(argShape(q).label)
    println(retShape(p))
    println(retShape(q))
    println(rereadShape(p).label)
    println(rereadShape(q).label)
    println(rereadRet(p))
    println(rereadRet(q))
}
