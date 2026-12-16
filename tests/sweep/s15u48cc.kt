inline fun <reified T> Any?.isOf(): Boolean = this is T

open class Base
class Child : Base()

fun main() {
    println("x".isOf<String>())
    println("x".isOf<Int>())
    println(null.isOf<String>())
    println(Child().isOf<Base>())
    println(Base().isOf<Child>())
    val list: List<Int> = listOf(1, 2)
    println(list.isOf<List<*>>())
}
