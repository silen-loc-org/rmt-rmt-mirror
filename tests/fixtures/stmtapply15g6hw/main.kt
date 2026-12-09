package p

class A(val n: Int) {
    fun u(a: A) { a.apply { println(n) } }
}
