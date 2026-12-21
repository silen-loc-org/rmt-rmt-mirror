class W<T>(val v: T)

fun fl(w: W<Long>, c: Boolean): Long = if (c) w.v else 0L

fun fd(w: W<Double>, c: Boolean): Double = if (c) w.v else 0.0

fun fz(w: W<Boolean>, c: Boolean): Boolean = if (c) w.v else false

fun fc(w: W<Char>, c: Boolean): Char = if (c) w.v else 'a'

fun main() {
    println(fl(W(5L), true))
    println(fl(W(5L), false))
    println(fd(W(2.5), true))
    println(fd(W(2.5), false))
    println(fz(W(true), true))
    println(fz(W(true), false))
    println(fc(W('z'), true))
    println(fc(W('z'), false))
    val w = W(5)
    val x: Int = if (w.v > 1) w.v else 0
    println(x)
    val c = W('q')
    val y: Char = if (c.v == 'q') c.v else 'a'
    println(y)
}
