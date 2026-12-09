import java.util.Optional

fun optIfPresent() {
    val o = Optional.of("abc")
    o.ifPresent { s -> println(s) }
}

fun main() {
    optIfPresent()
}
