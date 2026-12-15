data class Labeled<T : Comparable<T>>(val label: String, val value: T)

class Holder<T : Any>(val item: T) {
    fun show(): String = item.toString()
}

class Plain<T>(val item: T)

fun <T : Comparable<T>> pick(x: T, y: T): T = if (x > y) x else y

fun main() {
    val l = Labeled("speed", 3.5)
    println(l == Labeled("speed", 3.5))
    println(l.copy(label = "other"))
    println(l.hashCode() == Labeled("speed", 3.5).hashCode())
    println(Holder("h").show())
    println(Plain<String?>(null).item)
    println(pick(2, 5))
}
