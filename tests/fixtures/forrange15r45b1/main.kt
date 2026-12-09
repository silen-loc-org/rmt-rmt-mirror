fun g(s: Int, n: Int) { for (i in s..n step s) print(i); println() }
fun h(s: Int, n: Int) { for (i in s..n step 4) print(i); println() }
fun k(n: Int, step: Int) { for (i in 0..n * 2 step step) print(i); println() }
fun q(n: Int) { for (i in 0..n step 128) print(i); println() }
fun main() {
    g(3, 20)
    h(3, 20)
    k(10, 3)
    q(1000)
    for (i in 0..10 step 200) print(i)
    println()
}
