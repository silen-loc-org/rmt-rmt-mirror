package p

internal inline fun <reified T> loadRes(resource: String) =
    T::class.java.getResourceAsStream("/META-INF/${T::class.java.`package`.name.replace('.', '/')}/$resource")
        ?: error("Could not find '$resource' inside META-INF")
