inline fun <reified T : Enum<T>> String.hdr(): BD<String, T> = SB.enum<T>()

fun main() {
    val f = SB.enum<Color>()
    println(f.f("RED"))
}
