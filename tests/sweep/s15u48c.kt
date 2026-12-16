inline fun <reified T> Any?.isOf(): Boolean = this is T

fun pick(flag: Boolean): String? = if (flag) "p" else null

fun main() {
    println(null.isOf<String>())
    println("x".isOf<String>())
    var v: Int? = 7
    v = null
    println(v == null)
    println(v != null)
    var w: String? = pick(true)
    println(w?.length)
    w = null
    println(w == null)
    println(w ?: "dflt")
    var z: Long? = null
    z = 3L
    println(z == null)
}
