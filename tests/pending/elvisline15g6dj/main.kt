package p

import java.io.InputStream

fun a(n: String): InputStream = Thread.currentThread().contextClassLoader.getResourceAsStream("/x/$n")
    ?: error("Could not find '$n' inside META-INF")
