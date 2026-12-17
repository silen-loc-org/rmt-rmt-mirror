// lazy delegates whose lambda returns null: the declared type is the Lazy type argument (row 15u35a5).
class Holder {
    val name: String? by lazy { null }
}

fun main() {
    val lazyNull: String? by lazy { null }
    println(lazyNull ?: "null value")
    val n: Int? by lazy { null }
    println(n)
    println(Holder().name)
    val s: CharSequence? by lazy { null }
    println(s)
}
