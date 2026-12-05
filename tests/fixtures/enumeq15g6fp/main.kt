package p

enum class E { A, B }

fun f(x: E, y: E): Boolean = x == y

fun g(x: E?, y: E): Boolean = x == y

fun h(x: E, y: E?): Boolean = x != y

fun i(x: E): Boolean = x == E.A
