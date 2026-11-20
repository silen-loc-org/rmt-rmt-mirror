inline fun <reified T> classOf(): Class<*> = T::class.java

fun main() {
    println(classOf<String>())
    println(classOf<Int>())
}
