class Uri(val path: String, val query: String?) {
    fun withQuery(q: String?): Uri = Uri(path, q)
}

class Hit(val code: Int, val label: String)

class Holder(val raw: String?, val tag: String?)

fun make(code: Int, label: String): Hit = Hit(code, label)

fun argNoReread(h: Holder): Hit {
    val later = 3
    println(later)
    return make(1, h.raw?.let { it + "x" } ?: "none")
}

fun retNoReread(h: Holder): Int {
    val later = 4
    println(later)
    return h.raw?.let { it.length * 10 } ?: 0
}

fun argReread(h: Holder): Hit {
    val later = 5
    println(later)
    return make(2, h.tag?.let { h.tag + "!" } ?: "dflt")
}

fun retReread(h: Holder): String {
    val later = 6
    println(later)
    return h.tag?.let { h.tag + "?" } ?: "x"
}

fun argBlock(h: Holder): Hit {
    val later = 7
    println(later)
    return make(3, h.raw?.let { val k = it + "k"; k + "j" } ?: "blk")
}

fun argUri(u: Uri, flag: Boolean): Uri {
    val later = 8
    println(later)
    return Uri(u.path, u.query?.let { u.withQuery(u.query + "&" + flag).path } ?: u.path)
}

fun main() {
    val a = Holder("ab", null)
    val b = Holder(null, "tg")
    println(argNoReread(a).label + argNoReread(b).label)
    println(retNoReread(a) + retNoReread(b))
    println(argReread(a).label + argReread(b).label)
    println(retReread(a) + retReread(b))
    println(argBlock(a).label + argBlock(b).label)
    println(argUri(Uri("/p", "q=1"), true).path + argUri(Uri("/p", null), false).path)
}
