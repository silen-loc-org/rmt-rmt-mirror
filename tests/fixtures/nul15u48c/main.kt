inline fun <reified T> Any?.isOf(): Boolean = this is T

fun main() {
    println(null.isOf<String>())
    var v: Int? = 7
    v = null
    println(v == null)
    println(v != null)
    var w: String? = "a"
    w = null
    println(w == null)
}
