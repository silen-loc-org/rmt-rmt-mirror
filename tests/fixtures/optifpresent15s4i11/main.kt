import java.util.Optional

fun optIfPresent() {
    val o = Optional.of("abc")
    o.ifPresent { s -> println(s) }
}

fun optLength() {
    val o = Optional.of("abc")
    o.ifPresent { s -> println(s.length) }
}

fun optInt() {
    val p: Optional<Int> = Optional.of(3)
    p.ifPresent { n -> println(n) }
}

fun main() {
    optIfPresent()
    optLength()
    optInt()
}
