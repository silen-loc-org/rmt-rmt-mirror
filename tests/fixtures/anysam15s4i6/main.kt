import java.util.Optional
import java.util.HashMap

fun anyMap(): Int {
    val o: Optional<Any> = Optional.of("a")
    return o.map { s -> s.hashCode() }.orElse(0)
}

fun nullableMap(): Int {
    val o = Optional.ofNullable("a")
    return o.map { s -> s.length }.orElse(0)
}

fun anyForEach() {
    val m = HashMap<Any, Int>()
    m.forEach { k, v -> println(k) }
}


fun anyNullable(): Int {
    val o = Optional.ofNullable<Any?>(null)
    return o.map { s -> 1 }.orElse(0)
}

fun main() {
    println(anyMap())
    println(nullableMap())
    anyForEach()
    println(anyNullable())
}
