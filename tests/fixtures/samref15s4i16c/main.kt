import java.util.Optional

fun main() {
    val o = Optional.of("abc")
    println(o.filter("abc"::equals).isPresent)
}
