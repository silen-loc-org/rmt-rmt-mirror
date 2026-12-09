private val secret: String = "shh"

fun main() {
    val r = ::secret
    println(r.get())
    println(secret)
}
