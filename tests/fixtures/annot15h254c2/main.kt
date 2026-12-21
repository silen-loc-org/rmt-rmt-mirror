@Target(AnnotationTarget.CLASS)
annotation class Named

@Named
class X

fun main() {
    println("ok")
}
