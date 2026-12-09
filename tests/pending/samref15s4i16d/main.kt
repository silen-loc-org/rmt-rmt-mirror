import java.util.Optional

fun main() {
    val o = Optional.of("abc")
    println(o.map(String::length).get())
    val list = mutableListOf("", "a")
    list.removeIf(String::isEmpty)
    println(list)
}
