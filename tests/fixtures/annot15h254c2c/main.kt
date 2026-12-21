annotation class Mark

@Retention(AnnotationRetention.BINARY)
annotation class OnlyBin

@Mark
@OnlyBin
class Z

fun main() {
    println("ok")
}
