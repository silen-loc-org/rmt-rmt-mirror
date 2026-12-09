lateinit var top: String

fun known(): Boolean = ::top.isInitialized

fun main() {
    println(known())
    top = "a"
    println(::top.isInitialized)
}
