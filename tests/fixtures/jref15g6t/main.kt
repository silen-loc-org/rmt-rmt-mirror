import java.time.Period
import java.util.UUID

class Holder(val v: Int)

fun pick(): Any {
    val f: (String) -> UUID = UUID::fromString
    return f
}

fun pick2(): Any = UUID::fromString

fun pick3(): Any = Period::parse

fun main() {
    println(pick())
    println(pick2())
    println(pick3())
}
