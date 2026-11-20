open class Box<T : CharSequence>(val value: T) {
    fun length(): Int = value.length
}

fun main() {
    println(Box("abc").length())
}
