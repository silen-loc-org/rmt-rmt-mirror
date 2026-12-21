annotation class Mark

@Mark
class Plain

fun main() {
    println(Plain::class.java.isAnnotationPresent(Mark::class.java))
}
