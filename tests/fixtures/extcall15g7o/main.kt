inline fun <reified T : Enum<T>> String.hdr(): (String) -> T = SB.enum<T>()

fun main() {
    val f = "x".hdr<Color>()
    println(f("RED"))
}
