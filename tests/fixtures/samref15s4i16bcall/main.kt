import java.util.concurrent.FutureTask

fun task(): String = "t"

fun main() {
    val ft = FutureTask(::task)
    ft.run()
    println(ft.get())
}
