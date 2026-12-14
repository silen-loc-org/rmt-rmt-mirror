fun <T> chain(vararg xs: T?): List<T> {
    val out = ArrayList<T>()
    for (x in xs) out.add(x ?: continue)
    return out
}

fun main() {
    println(chain(1, null, 3))
}
