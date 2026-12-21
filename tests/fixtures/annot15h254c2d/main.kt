annotation class Mark

@Mark
class Plain

fun main() {
    println(Plain::class.java.annotations.size)
}
